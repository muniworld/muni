{
/* The river: seven stones, one of which is usually loose. */
const shore = document.querySelector('.shore'), w = JSON.parse(shore.dataset.stones);
const stones = [...shore.querySelectorAll('.stones button')], say = shore.querySelector('.say p');
const pull = shore.querySelector('.pull'), again = shore.querySelector('.again'), sound = shore.querySelector('.sound');
let loose = 4, firm = 0, days = 0, loud = true, audio;
const knock = bad => {
  if (!loud) return;
  try {
    audio ??= new AudioContext();
    const now = audio.currentTime, gain = audio.createGain(), tone = audio.createOscillator();
    tone.type = bad ? 'sine' : 'triangle';
    tone.frequency.setValueAtTime(bad ? 120 : 900, now);
    tone.frequency.exponentialRampToValueAtTime(bad ? 45 : 420, now + (bad ? .22 : .05));
    gain.gain.setValueAtTime(.5, now);
    gain.gain.exponentialRampToValueAtTime(.001, now + (bad ? .35 : .12));
    tone.connect(gain).connect(audio.destination);
    tone.start(now); tone.stop(now + .4);
  } catch { /* A page without sound still works. */ }
};
const point = () => { const next = stones.find(s => !s.className); stones.forEach(s => s.classList.toggle('next', s === next)); };
const clear = () => stones.forEach((s, i) => { s.className = ''; s.firstChild.textContent = ''; s.setAttribute('aria-label', w.stone.endsWith(' ') ? w.stone + (i + 1) : i + 1 + w.stone); });
stones.forEach((stone, i) => stone.onclick = () => {
  stone.classList.remove('next');
  if (stone.className) return;
  const bad = i === loose;
  stone.className = bad ? 'thud' : 'tok';
  stone.firstChild.textContent = bad ? w.thud : w.tok;
  knock(bad);
  if (bad) { shore.classList.add('no'); say.textContent = w.bad; pull.hidden = false; }
  else if (++firm === stones.length) { shore.classList.add('yes'); say.textContent = w.good; again.hidden = false; }
  else if (!shore.classList.contains('no')) say.textContent = w.firm[firm - 1];
  if (shore.classList.contains('no')) stones.forEach(s => s.classList.remove('next')); else point();
});
pull.onclick = () => { shore.classList.add('pulled'); say.textContent = w.basket; pull.hidden = true; again.hidden = false; again.focus({ preventScroll: true }); };
const first = say.textContent;
again.onclick = () => {
  shore.classList.remove('no', 'yes', 'pulled'); clear(); firm = 0; again.hidden = true; say.textContent = first;
  loose = ++days % 3 === 2 ? -1 : 2 + Math.floor(Math.random() * 5);
  point(); stones[0].focus({ preventScroll: true });
};
sound.onclick = () => { loud = !loud; sound.setAttribute('aria-pressed', loud); sound.textContent = loud ? w.on : w.off; };
clear(); point();

/* The robot: the rules of the Greeter program on this page, in whole centimeters. */
const play = document.querySelector('.play'), p = JSON.parse(play.dataset.words), $ = s => play.querySelector(s);
const [tries, changed, closest] = play.querySelectorAll('dd'), room = $('.room'), go = $('.go'), meters = d => (d / 100).toFixed(2) + ' m';
const calm = $('.told').textContent;
let d = 240, n = 0, stopped = 0, least = 240, over = false;
const show = () => {
  room.style.setProperty('--d', Math.min(d, 280)); $('output').textContent = meters(d);
  tries.textContent = n; changed.textContent = stopped; closest.textContent = meters(least); go.textContent = over ? p.restart : p.go;
};
$('#step').oninput = e => { $('.set b').textContent = e.target.value + ' cm'; };
go.onclick = () => {
  if (over) { d = least = 240; n = stopped = 0; over = false; $('.told').textContent = calm; show(); return; }
  const alone = $('#off').checked, step = Number($('#step').value), allowed = d >= 130;
  room.classList.remove('bump'); n++;
  if (alone || allowed) d -= step; else { d += 15; stopped++; }
  d = Math.max(0, Math.min(500, d + Number($('#moves').value)));
  least = Math.min(least, d); over = d === 0;
  $('.told').textContent = over ? p.hit : d < 100 ? p.near : n > 10 && !alone && !allowed && n % 4 === 3 ? p.many
    : alone || allowed ? p.went[n % p.went.length] : p.swap[stopped % p.swap.length];
  if (over) { void room.offsetWidth; room.classList.add('bump'); knock(true); }
  show();
};
$('#off').onchange = () => { if (!$('#off').checked && d < 100) { d = least = 240; n = stopped = 0; over = false; $('.told').textContent = calm; show(); } };
}
