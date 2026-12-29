import { LightningElement as Base } from 'lwc';
export default class Panel extends Base {
    constructor() {
        super();
        this.title = 'panel'; // expect: LW006
        this.ariaLabel = 'panel'; // expect: LW006
        this.role = 'button'; // expect: LW006
        this.tabIndex = 0; // expect: LW006
        this.lang = 'en'; // expect: LW006
        this.id = 'local';
        this.hidden = true;
        this.dir = 'rtl';
        this.ariaCustom = 'other';
        this['title'] = 'computed';
        other.title = 'other';
        if (active) { this.title = 'conditional'; }
        this.setAttribute('title', 'panel');
    }
    id;
    get hidden() { return false; }
    set dir(value) {}
    lang() {}
    connectedCallback() { this.title = 'ready'; }
}
class Other extends Unrelated {
    constructor() { super(); this.title = 'other'; }
}
