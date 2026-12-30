window.top; // expect: AU008
window['opener']; // expect: AU008
top.location; // expect: AU008
this.opener; // expect: AU008
setImmediate(fn); // expect: AU008
window.setImmediate(fn); // expect: AU008
eval(code);
other.top;
function local(window, top, setImmediate) { window.top; top.location; setImmediate(); this.top; }
function computed(top) { window[top]; }
