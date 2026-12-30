document.querySelector('x'); // expect: LW009
window.document.querySelectorAll('x'); // expect: LW009
other.document.getElementsByClassName('x'); // expect: LW009
document.getElementsByName('x'); // expect: LW009
document.getElementsByTagName('x'); // expect: LW009
document[getElementsByTagNameNS]('x'); // expect: LW009
document?.getElementById('x'); // expect: LW009
function local(document) { document.querySelector('x'); } // expect: LW009
document['querySelector']('x');
this.template.querySelector('x');
document.createElement('x');
const method = document.querySelector;
(document?.querySelector)('x');
(window?.document).querySelector('x');
