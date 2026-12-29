import { executeGlobalControllerRawResponse } from 'aura'; // expect: LP016
import {
    executeGlobalControllerRawResponse as local // expect: LP016
} from 'aura';
import { other as alias } from 'aura';
import { executeGlobalControllerRawResponse as safe } from 'c/helper';
