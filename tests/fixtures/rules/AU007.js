document.querySelector('div');
document.body.unknown;
document.querySelector.apply(null, args);
document.invalid; // expect: AU007
document['querySelector']; // expect: AU007
window.document.querySelector.unknown; // expect: AU007
function local(document) { document.invalid; }
function computed(document) { window[document].missing; }
