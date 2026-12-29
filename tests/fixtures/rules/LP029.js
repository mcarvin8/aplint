const lazy = import('forcegen/lazy'); // expect: LP029
import 'forcegen/hidden'; // expect: LP029
export * from 'forcegen/hidden'; // expect: LP029
export { value } from 'forcegen/other'; // expect: LP029
function load() { return import(`forcegen/widget`); } // expect: LP029
import 'forcegen';
import 'forcegenExtra/hidden';
import './forcegen/relative';
import(`forcegen/${widget}`);
import('forcegen/' + name);
