import { getModule } from 'aura'; // expect: LP019
import {
    getModule as local // expect: LP019
} from 'aura';
import { other as alias } from 'aura';
import { getModule as safe } from 'c/helper';
