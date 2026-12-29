process; // expect: LP028
process.env.NODE_ENV; // expect: LP028
global.process.env.MODE; // expect: LP028
global.process; // expect: LP028
process['env']; // expect: LP028
global[process]; // expect: LP028
process.env[key]; // expect: LP028
process.env['MODE'];
global.process.env['MODE'];
global['process'];
window.process;
use(process);
function local(process) {
    process.env;
    process;
    global.process;
    { process.env; } // expect: LP028
}
function hoisted() {
    process.env;
    var process;
}
(process); // expect: LP028
