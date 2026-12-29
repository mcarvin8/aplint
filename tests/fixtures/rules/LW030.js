import { track as observe } from 'lwc';
@track // expect: LW030
class Panel {
    @track state = {};
    @track static data; // expect: LW030
    @track refresh() {} // expect: LW030
    @track get value() { return 1; } // expect: LW030
    @track() items; // expect: LW030
    @track('x') static flag; // expect: LW030
    @observe method() {}
    @other.track f() {}
    @api @track combined;
}
