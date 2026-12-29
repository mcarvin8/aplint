import { registerModule } from 'aura'; // expect: LP024
import {
    registerModule as local // expect: LP024
} from 'aura';
import { other as alias } from 'aura';
import { registerModule as safe } from 'c/helper';
