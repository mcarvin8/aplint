import search from '@salesforce/apex/AccountController.search';
import resumeRequest from '@salesforce/apexContinuation/ns.Service.resume';
import { default as named } from '@salesforce/apex/C.method';
import helper from 'c/helper';
import similar from '@salesforce/apexExtra/C.method';
import { refreshApex } from '@salesforce/apex';

search();
search({ term: 'a' });
resumeRequest({ id: 1 });
search('a'); // expect: LT004
search(42); // expect: LT004
search(false); // expect: LT004
search(null); // expect: LT004
search([1]); // expect: LT004
search(`term ${query}`); // expect: LT004
search(/x/); // expect: LT004
search(1n); // expect: LT004
search({}, {}); // expect: LT004
resumeRequest('id'); // expect: LT004
resumeRequest(1, 2); // expect: LT004

const term = 'a';
const items = [];
const template = `term`;
const params = { term };
let mutable = 1;
search(term); // expect: LT004
search(items); // expect: LT004
search(template); // expect: LT004
search(params);
search(mutable);
search(unresolved);
search(undefined);
search(buildParams());
search(...args);
search.call(null, 42);
named(1);
helper(1, 2);
similar(true);
refreshApex('x');
function shadow(search) { search('x'); }
function nested(term) {
    search(term);
    search(items); // expect: LT004
}
class Panel {
    @wire(search, { term: '$term' }) results;
    run() { return search(123); } // expect: LT004
}
