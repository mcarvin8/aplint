import { executeGlobalControllerWithCallback } from 'aura'; // expect: LP017
import {
    executeGlobalControllerWithCallback as local // expect: LP017
} from 'aura';
import { other as alias } from 'aura';
import { executeGlobalControllerWithCallback as safe } from 'c/helper';
