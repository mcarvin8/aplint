import { LightningElement, api } from 'lwc';
export default class Panel extends LightningElement {
    @api count;
    @api get value() { return this._value; }
    set value(next) { this._value = next; }
    @api reset() {}
    run(other) {
        this.count = 1; // expect: LW003
        this.count += 2; // expect: LW003
        this.value = other; // expect: LW003
        this[count] = 4; // expect: LW003
        const update = () => { this.count = 5; }; // expect: LW003
        function local() { this.count = 6; }
        const callback = function() { this.count = 7; };
        class Inner {
            @api label;
            run() {
                this.count = 8;
                this.label = 'new'; // expect: LW003
            }
        }
        this.count = 9; // expect: LW003
        this['count'] = 10;
        this.count++;
        this.count.value = 1;
        other.count = 1;
        this.reset = other;
        this.local = 0;
    }
}
