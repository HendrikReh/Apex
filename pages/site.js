const film = document.querySelector('#film video');
const toggle = document.getElementById('toggle');
const still = matchMedia('(prefers-reduced-motion: reduce)').matches;

let wanted = !still;
function update() {
  toggle.textContent = wanted ? 'Pause film' : 'Play film';
  // Browsers may refuse to start it, for example to save power. Then the button says so.
  if (wanted) film.play().catch(() => { wanted = false; toggle.textContent = 'Play film'; });
  else film.pause();
}
toggle.hidden = false;
toggle.addEventListener('click', () => { wanted = !wanted; update(); });
update();
