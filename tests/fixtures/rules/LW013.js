import { api, api as publicProp } from 'lwc';
class Card { // expect: LW013, LW013, LW013
    @api Title;
    @api get _name() { return ''; }
    @api Refresh() {}
    @api lower;
    @publicProp Alias;
    @other.api Other;
    @api 'Quoted';
}
class Other { // expect: LW013
    @api $label;
}
