import { getRecord as record } from 'lightning/uiRecordApi';
import apex from '@salesforce/apex/Controller.getData';
import custom from 'c/custom';
import * as ns from 'lightning/uiRecordApi';
import { bad as getInfo } from 'experience/siteApi';
import { Wrong } from 'commerce/storeApi';
import { ItemAdapter } from 'commerce/nested/storeApi';
import { getSomething } from 'experience/wrong';
import { adapter } from 'lightning/.hidden';
const local = () => {};
class Panel {
    @wire(record) row;
    @wire(apex, {}) rows;
    @wire(custom) invalid; // expect: LW018
    @wire(ns) namespace; // expect: LW018
    @wire(local) field; // expect: LW018
    @wire(missing) other; // expect: LW018
    @wire(getInfo) info; // expect: LW018
    @wire(Wrong) store; // expect: LW018
    @wire(ItemAdapter) nested; // expect: LW018
    @wire(getSomething) wrong; // expect: LW018
    @wire(adapter) hidden; // expect: LW018
    @other(missing) unrelated;
}
function scoped(record) {
    class Nested {
        @wire(record) data; // expect: LW018
    }
}
