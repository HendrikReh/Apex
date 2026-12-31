//! One destination at a time. Only the flight rules decide when a jump happens.

use std::{
    sync::{Arc, Mutex, atomic::{AtomicBool, Ordering::Relaxed}},
    thread::{Builder, JoinHandle},
    time::Instant,
};
use bevy::{prelude::*, render::{render_asset::RenderAssets, texture::GpuImage}};
use crate::{play::{Course, Leap, Life, Screen}, scene::Drift};

struct Job {
    seed: u64,
    stop: Arc<AtomicBool>,
    worker: JoinHandle<Image>,
}

#[derive(Resource, Default)]
pub struct Destination {
    job: Option<Job>,
    ready: Option<(u64, Handle<Image>)>,
}

impl Drop for Destination {
    fn drop(&mut self) {
        if let Some(job) = &self.job { job.stop.store(true, Relaxed); }
    }
}

// Measure through render asset preparation, including queueing. This is not a GPU execution timer.
#[derive(Resource, Clone, Default)]
pub struct Upload(Arc<Mutex<Option<Submission>>>);

struct Submission {
    id: AssetId<Image>,
    since: Instant,
}

pub fn uploaded(upload: Res<Upload>, images: Res<RenderAssets<GpuImage>>,
    bins: Option<Res<bevy::pbr::BinUnpackingBindGroups>>, uniforms: Option<Res<bevy::pbr::UniformAllocationBindGroups>>,
    mut last: Local<(usize, usize)>) {
    if let (Some(bins), Some(uniforms)) = (bins, uniforms) {
        let counts = (bins.len(), uniforms.len());
        if *last != counts {
            eprintln!("APEX_VIEWS bins={} uniforms={}", counts.0, counts.1);
            *last = counts;
        }
    }
    let mut pending = upload.0.lock().unwrap();
    if let Some(submission) = pending.as_ref() && images.get(submission.id).is_some() {
        eprintln!("APEX_SKY render_ready={:?}", submission.since.elapsed());
        *pending = None;
    }
}

fn generate(seed: u64, stop: &AtomicBool, measure: bool) -> Image {
    let start = Instant::now();
    let image = super::nebula(seed, stop);
    if measure { eprintln!("APEX_SKY seed={seed} generation={:?} cancelled={}", start.elapsed(), stop.load(Relaxed)); }
    image
}

fn submit(image: Image, images: &mut Assets<Image>, upload: Option<&Upload>) -> Handle<Image> {
    let start = Instant::now();
    let handle = images.add(image);
    if let Some(probe) = upload {
        *probe.0.lock().unwrap() = Some(Submission { id: handle.id(), since: start });
        eprintln!("APEX_SKY submit={:?}", start.elapsed());
    }
    handle
}

impl Destination {
    fn poll(&mut self, want: Option<u64>, images: &mut Assets<Image>, upload: Option<&Upload>) {
        if self.ready.as_ref().is_some_and(|(seed, _)| Some(*seed) != want) {
            self.ready = None;
            if upload.is_some() { eprintln!("APEX_SKY released unused destination"); }
        }
        if let Some(job) = &self.job {
            if Some(job.seed) != want { job.stop.store(true, Relaxed); }
            // Even a cancelled job owns its six faces until it stops.
            if !job.worker.is_finished() { return; }
            let job = self.job.take().unwrap();
            if let Ok(image) = job.worker.join() && !job.stop.load(Relaxed) {
                self.ready = Some((job.seed, submit(image, images, upload)));
            }
        }
        let Some(seed) = want.filter(|_| self.ready.is_none()) else { return };
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let measure = upload.is_some();
        if let Ok(worker) = Builder::new().name("destination".into()).spawn(move || generate(seed, &flag, measure)) {
            self.job = Some(Job { seed, stop, worker });
        }
    }

    pub fn take(&mut self, seed: u64, images: &mut Assets<Image>, upload: Option<&Upload>) -> Handle<Image> {
        let start = Instant::now();
        if let Some((key, handle)) = self.ready.take() && key == seed {
            if upload.is_some() { eprintln!("APEX_SKY seed={seed} prepared wait={:?}", start.elapsed()); }
            return handle;
        }
        // Startup, a direct view, or a late job. Never show a stale or partially filled cube.
        let pending = self.job.take().and_then(|job| {
            if job.seed != seed { job.stop.store(true, Relaxed); }
            job.worker.join().ok().filter(|_| !job.stop.load(Relaxed))
        });
        let image = pending.unwrap_or_else(|| generate(seed, &AtomicBool::new(false), upload.is_some()));
        if upload.is_some() { eprintln!("APEX_SKY seed={seed} fallback wait={:?}", start.elapsed()); }
        submit(image, images, upload)
    }
}

/// Run after arrival consumes the prepared handle, including on the frame that changes systems.
pub fn prepare(screen: Res<State<Screen>>, life: Res<Life>, course: Res<Course>, drift: Res<Drift>,
    mut dest: ResMut<Destination>, mut images: ResMut<Assets<Image>>, probe: Option<Res<Upload>>) {
    let want = course.to.filter(|&to| *screen.get() == Screen::Flight && course.leap != Leap::Idle && to != life.0.system)
        .map(|to| drift.0.systems[to].seed);
    if want.is_some() || dest.job.is_some() || dest.ready.is_some() {
        dest.poll(want, &mut images, probe.as_deref());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{sync::mpsc, thread, time::Duration};

    fn finished(dest: &Destination) {
        let start = Instant::now();
        while !dest.job.as_ref().unwrap().worker.is_finished() {
            assert!(start.elapsed() < Duration::from_secs(30));
            thread::sleep(Duration::from_millis(1));
        }
    }

    #[test]
    fn cancelled_work_cannot_win_even_if_the_same_destination_is_reselected() {
        let mut images = Assets::default();
        let (send, receive) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let worker = thread::spawn(move || { receive.recv().unwrap(); Image::default() });
        let mut dest = Destination { job: Some(Job { seed: 1, stop: stop.clone(), worker }), ready: None };
        dest.poll(Some(2), &mut images, None);
        dest.poll(Some(1), &mut images, None);
        assert!(stop.load(Relaxed));
        assert!(Arc::ptr_eq(&stop, &dest.job.as_ref().unwrap().stop));
        send.send(()).unwrap();
        finished(&dest);
        dest.poll(Some(1), &mut images, None);
        assert!(dest.ready.is_none() && images.is_empty());
        assert!(!Arc::ptr_eq(&stop, &dest.job.as_ref().unwrap().stop));
        dest.poll(None, &mut images, None);
        if dest.job.is_some() { finished(&dest); }
        dest.poll(None, &mut images, None);
        assert!(dest.job.is_none() && dest.ready.is_none() && images.is_empty());
    }

    #[test]
    fn prepared_sky_matches_direct_pixels_and_is_consumed_once() {
        let seed = crate::galaxy::Galaxy::new(1984, crate::career::SYSTEMS).systems[1].seed;
        let mut images = Assets::default();
        let mut dest = Destination::default();
        dest.poll(Some(seed), &mut images, None);
        finished(&dest);
        dest.poll(Some(seed), &mut images, None);
        let id = dest.ready.as_ref().unwrap().1.id();
        let handle = dest.take(seed, &mut images, None);
        assert_eq!(handle.id(), id);
        assert!(dest.ready.is_none() && dest.job.is_none());
        let direct = generate(seed, &AtomicBool::new(false), false);
        assert!(images.get(&handle).unwrap().data == direct.data);
        dest.ready = Some((seed, handle));
        dest.poll(None, &mut images, None);
        assert!(dest.ready.is_none());
    }
}
