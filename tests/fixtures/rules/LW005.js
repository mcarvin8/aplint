setTimeout(run, 0); // expect: LW005
setInterval(run, 100); // expect: LW005
requestAnimationFrame(render); // expect: LW005
window.setTimeout(run); // expect: LW005
window['setInterval'](run); // expect: LW005
window[requestAnimationFrame](render); // expect: LW005
window?.requestAnimationFrame(render); // expect: LW005
window.clearTimeout(id);
window[`setTimeout`](run);
other.setInterval(run);
const ref = setTimeout;
function local(window, setTimeout) {
    setTimeout(run);
    window.setInterval(run);
    return () => window['requestAnimationFrame'](render);
}
// eslint-disable-next-line @lwc/lwc/no-async-operation
setTimeout(run);
window.setTimeout(run); // eslint-disable-line @lwc/lwc/no-async-operation
