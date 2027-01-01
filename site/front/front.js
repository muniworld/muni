{
/* Muni does not speak. Whatever people say, he answers by doing something, until they are silent too. */
const hush = document.querySelector('.hush'), w = JSON.parse(hush.dataset.words), old = hush.querySelector('.old'), did = hush.querySelector('.did');
const [odds, said] = hush.querySelectorAll('.odds b'), bar = hush.querySelector('.bar i'), box = hush.querySelector('.lines'), still = did.textContent;
let left = [], talked = 0, audio;
const knock = bad => {
  try {
    audio ??= new AudioContext();
    const now = audio.currentTime, gain = audio.createGain(), tone = audio.createOscillator();
    tone.type = bad ? 'sine' : 'triangle';
    tone.frequency.setValueAtTime(bad ? 120 : 900, now);
    tone.frequency.exponentialRampToValueAtTime(bad ? 45 : 420, now + (bad ? .22 : .05));
    gain.gain.setValueAtTime(.4, now);
    gain.gain.exponentialRampToValueAtTime(.001, now + (bad ? .35 : .12));
    tone.connect(gain).connect(audio.destination);
    tone.start(now); tone.stop(now + .4);
  } catch { /* A page without sound still works. */ }
};
const act = (text, face) => { did.textContent = text; old.setAttribute('class', 'old'); void old.getBoundingClientRect(); if (face) old.classList.add('m-' + face); };
const chance = x => { odds.textContent = bar.style.width = x + '%'; };
const button = (text, press, kind = '') => { const b = document.createElement('button'); b.type = 'button'; b.textContent = text; b.className = kind; b.onclick = press; box.append(b); return b; };
const offer = () => {
  box.replaceChildren();
  // Two lines to choose from. Each one comes back only after all the others were used.
  while (left.length < 2) left.push(...w.lines.filter(l => !left.includes(l)).sort(() => Math.random() - .5));
  const two = left.slice(0, 2);
  two.forEach(line => button(line[0], () => {
    left = left.filter(l => l !== line).sort(() => Math.random() - .5);
    said.textContent = ++talked; act(line[1], line[2]); chance(line[3] ?? 0);
    if (line[2] === 'tap') knock(line[4]);
    offer();
  }));
  if (talked >= 5) button(w.quiet, silence, 'deep');
};
const silence = () => {
  box.replaceChildren(); let s = 0; act('…'); chance(0);
  const wait = setInterval(() => {
    chance(25 * ++s);
    if (s < 4) { act(w.wait[s - 1], s === 3 && 'tap'); if (s === 3) knock(); return; }
    clearInterval(wait); act(w.won, 'smile'); knock();
    const end = document.createElement('p'); end.textContent = w.end.replace('#', talked); box.append(end);
    const share = button(w.share, () => navigator.clipboard.writeText(w.dare.replace('#', talked) + ' ' + document.querySelector('[rel=canonical]').href).then(() => { share.textContent = w.copied; }, () => { share.textContent = w.failed; }), 'deep');
    button(w.again, begin);
  }, 1000);
};
const begin = () => { talked = 0; said.textContent = 0; left = []; chance(0); act(still); offer(); };
begin();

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
