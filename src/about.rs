//! What the About dialog says.

use bevy::render::renderer::RenderAdapterInfo;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const TAGLINE: &str = "Trade, fight and find your way through the Sallow Drift.";
pub const COPYRIGHT: &str = "© 2026 Hendrik Reh";
pub const LICENCE: &str = "Free for noncommercial use under the PolyForm Noncommercial License 1.0.0.";
pub const ENGINE: &str = "Bevy 0.20.1, written in Rust";
pub const THANKS: &str = "Bevy is open source, licensed under MIT or Apache 2.0.";

/// Technical details, the ones worth adding to a bug report first.
pub fn facts(graphics: Option<&RenderAdapterInfo>, picture: Option<String>, frame_ms: Option<f64>) -> Vec<(&'static str, String)> {
    let system = std::fs::read_to_string("/System/Library/CoreServices/SystemVersion.plist").ok().and_then(|s| product_version(&s));
    let mut facts = vec![
        ("System", system.map_or("macOS".into(), |v| format!("macOS {v}, {}", std::env::consts::ARCH))),
        ("Graphics", graphics.map_or("unknown".into(), |g| format!("{}, {:?}", g.name, g.backend))),
    ];
    facts.extend(picture.map(|p| ("Picture", p)));
    if let Some(ms) = frame_ms.filter(|ms| *ms > 0.0) {
        facts.push(("Frame time", format!("{ms:.1} ms, {:.0} per second", 1000.0 / ms)));
    }
    facts.extend([
        ("Engine", ENGINE.to_string()),
        ("Made with", "Blender for the models, synthesised sound and music".into()),
        ("Career file", "~/Library/Application Support/Apex".into()),
    ]);
    facts
}

fn product_version(plist: &str) -> Option<String> {
    let after = plist.split_once("<key>ProductVersion</key>")?.1;
    Some(after.split_once("<string>")?.1.split_once("</string>")?.0.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_engine_version_is_the_one_we_build_with() {
        let lock = include_str!("../Cargo.lock");
        let bevy = lock.split_once("name = \"bevy\"\nversion = \"").unwrap().1.split_once('"').unwrap().0;
        assert!(ENGINE.starts_with(&format!("Bevy {bevy},")), "{ENGINE}, but Cargo.lock has {bevy}");
    }

    #[test]
    fn the_licence_is_the_one_in_the_repository() {
        let file = include_str!("../LICENSE.md");
        assert!(LICENCE.contains(file.lines().find_map(|l| l.strip_prefix("# ")).unwrap()));
        assert!(file.starts_with(&format!("Required Notice: {}", COPYRIGHT.replace('©', "Copyright"))));
        assert_eq!(env!("CARGO_PKG_LICENSE"), "PolyForm-Noncommercial-1.0.0");
    }

    #[test]
    fn the_system_version_is_read_from_the_plist() {
        assert_eq!(product_version("<key>ProductVersion</key>\n\t<string>15.6.1</string>").as_deref(), Some("15.6.1"));
        assert_eq!(product_version("nothing here"), None);
    }
}
