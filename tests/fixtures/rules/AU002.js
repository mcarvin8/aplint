Array.prototype.map.call(items, fn);
Math.random();
Array.missing(); // expect: AU002
Object['keys']; // expect: AU002
window.Math.unknown; // expect: AU002
Array.prototype.map.bad; // expect: AU002
function local(Array) { Array.missing(); }
function computed(Array) { window[Array].missing; }
