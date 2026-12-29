import(moduleName); // expect: LP007
import('c/' + name); // expect: LP007
import(`c/${name}`); // expect: LP007
function nested() { return import(resolveName()); } // expect: LP007
import('c/static');
import(`c/template`);
import(42);
