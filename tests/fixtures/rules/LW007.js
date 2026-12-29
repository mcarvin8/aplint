import { LightningElement as Base } from 'lwc';
export default class Panel extends Base { // expect: LW007, LW007
    static observedAttributes = ['role'];
    attributeChangedCallback(name, oldValue, newValue) {}
}
class Other extends Base { // expect: LW007
    static get observedAttributes() { return ['title']; }
}
class Allowed extends Base {
    observedAttributes = [];
    static attributeChangedCallback() {}
    static ['observedAttributes'] = [];
    ['attributeChangedCallback']() {}
}
class Local extends Other {
    static observedAttributes = [];
    attributeChangedCallback() {}
}
const Expression = class extends Base {
    static observedAttributes = [];
};
