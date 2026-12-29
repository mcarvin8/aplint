import { getEventDef } from 'aura'; // expect: LP018
import {
    getEventDef as local // expect: LP018
} from 'aura';
import { other as alias } from 'aura';
import { getEventDef as safe } from 'c/helper';
