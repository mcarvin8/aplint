import { dispatchGlobalEvent } from 'aura'; // expect: LP012
import {
    dispatchGlobalEvent as local // expect: LP012
} from 'aura';
import { other as alias } from 'aura';
import { dispatchGlobalEvent as safe } from 'c/helper';
