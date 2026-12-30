import type { Wire } from 'wire-service'; // expect: LP031
import type { hidden, LightningElement } from 'lwc'; // expect: LW008
import { type internal, api, createContextProvider } from 'lwc'; // expect: LW008, LP004
import type { createElement } from 'lwc';
import type { getRecord } from 'lightning/uiRecordApi';
import type { Context } from 'lightning/empApi';
export type { unsupported } from 'lwc'; // expect: LW008
export type RecordAdapter = typeof getRecord; // expect: LW017
export type Environment = typeof process.env;
export type Aura = typeof $A; // expect: LP001
import type { api as publicProp, wire as adapter } from 'lwc';
import type { getRecord as read } from 'lightning/uiRecordApi';
type Wrapped<T> = T & { $A: string }; // expect: LP001
type Response = ReturnType<typeof read>; // expect: LW017
