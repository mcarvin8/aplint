element.innerHTML = html; // expect: LW012
element['outerHTML']; // expect: LW012
element.insertAdjacentHTML('beforeend', html); // expect: LW012
element[innerHTML]; // expect: LW012
innerHTML.value; // expect: LW012
element?.innerHTML; // expect: LW012
const innerHTML = 'x';
element.textContent = innerHTML;
element['inner' + 'HTML'];
