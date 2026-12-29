import { api as exposed } from 'lwc';
class Card {
    @api() count; // expect: LW028
    @api('x') configured; // expect: LW028
    @api static reset() {} // expect: LW028
    @api static label; // expect: LW028
    @api visible = true; // expect: LW028
    @api enabled = false;
    @api text = 'true';
    @api slot; // expect: LW028
    @api part; // expect: LW028
    @api dataset; // expect: LW028
    @api dataId; // expect: LW028
    @api database;
    @api data;
    @api onclick; // expect: LW028
    @api onClick;
    @api tabindex; // expect: LW028
    @api bgcolor; // expect: LW028
    @api contenteditable; // expect: LW028
    @api contextmenu; // expect: LW028
    @api maxlength; // expect: LW028
    @api maxvalue; // expect: LW028
    @api tabIndex;
    @api get value() { return 1; }
    @api set value(v) {} // expect: LW028
    @api get other() { return 2; }
    set other(v) {}
    @exposed alias = true;
    @other.api another = true;
    @api name_withUpper;
    @other() valid;
    @api data2;
    @api onchange = true; // expect: LW028, LW028
}
class Second {
    @api visible;
    @api static [accesskey]; // expect: LW028, LW028
    @api 'slot';
    @api refresh() {}
    @api refresh() {} // expect: LW028
}
