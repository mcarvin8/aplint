import { executeControllerWithClientSideActionDef } from 'aura'; // expect: LP014
import {
    executeControllerWithClientSideActionDef as local // expect: LP014
} from 'aura';
import { other as alias } from 'aura';
import { executeControllerWithClientSideActionDef as safe } from 'c/helper';
