const event = new Event('change'); // expect: LW019
this.dispatchEvent(new Event('save')); // expect: LW019
new CustomEvent('change');
new window.Event('change');
Event('change');
function local(Event) {
    return () => new Event('change');
}
