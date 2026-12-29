import 'lwc'; // expect: LW008
import fallback, * as all from 'lwc'; // expect: LW008, LW008
import { api as publicApi, hidden as local } from 'lwc'; // expect: LW008
import { wire, track, LightningElement } from 'lwc';
export { api as visible, internal as wire } from 'lwc'; // expect: LW008
export * from 'lwc'; // expect: LW008
export {} from 'lwc'; // expect: LW008
export { hidden } from 'c/other';
export { publicApi };
