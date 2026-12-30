import { LightningElement, api, wire, track } from 'lwc';
import { getRecord } from 'lightning/uiRecordApi';
export default class Panel extends LightningElement {
    constructor() {
        super();
        this.title = 'hi'; // expect: LW006
    }
    @api count!: number;
    @wire(getRecord, { recordId: '$id' }) row?: unknown;
    @wire(getRecord!) asserted?: unknown; // expect: LW017, LW031
    @wire(getRecord as typeof getRecord) cast?: unknown; // expect: LW017, LW031, LW017
    @wire() invalid?: unknown; // expect: LW031
    run(): void {
        this.count = 1; // expect: LW003
        (this as Panel).count = 2;
        this.template!.children;
        (this.template as ShadowRoot).children;
        this.template.querySelector('div')!.innerHTML = 'text'; // expect: LW012
    }
}
class Wrapped extends (LightningElement as typeof LightningElement) {
    @api title!: string;
    run() { this.title = 'changed'; } // expect: LW003
}
class Decorators {
    @(api as typeof api) title!: string;
    @(wire as typeof wire)(getRecord) record?: unknown; // expect: LW017
    @wire(getRecord, {} satisfies object) details?: unknown; // expect: LW031
}
class ApiCasts extends (LightningElement as typeof LightningElement) {
    @(api as typeof api) static Foo!: string;
    @(track as typeof track) static value: string;
    @(api as typeof api)() field!: number;
    @(track as typeof track)() other!: string;
    constructor() {
        super();
        this.title = 'hi';
    }
}
