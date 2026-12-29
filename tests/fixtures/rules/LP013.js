import { executeGlobalController } from 'aura'; // expect: LP013
import {
    executeGlobalController as local // expect: LP013
} from 'aura';
import { other as alias } from 'aura';
import { executeGlobalController as safe } from 'c/helper';
