import { getRecord } from 'lightning/uiRecordApi';
class Panel {
    @wire missing; // expect: LW031
    @wire() empty; // expect: LW031
    @wire('foo') literal; // expect: LW031
    @wire(obj.adapter, config) both; // expect: LW031, LW031
    @wire(getRecord, null) invalid; // expect: LW031
    @wire(getRecord) static field; // expect: LW031
    @wire(getRecord) static method() {} // expect: LW031
    @wire(getRecord) get value() { return 1; } // expect: LW031
    @wire(getRecord) set value(v) {} // expect: LW031
    @wire(getRecord) result;
    @wire(getRecord, { recordId: '$id' }) callback({ data, error }) {}
    @wire(getRecord, {}, extra) more;
    @other() ignored;
    @other plain;
}
