import { unstable_executeGlobalControllerPrivileged } from 'aura'; // expect: LP015
import {
    unstable_executeGlobalControllerPrivileged as local // expect: LP015
} from 'aura';
import { other as alias } from 'aura';
import { unstable_executeGlobalControllerPrivileged as safe } from 'c/helper';
