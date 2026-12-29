$A.get('x'); // expect: LP001
window.$A; // expect: LP001
function local($A) { // expect: LP001
    return $A; // expect: LP001
}
window['$A'];
const other = '$A';
