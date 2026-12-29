import { sanitizeDOM } from 'aura'; // expect: LP026
import {
    sanitizeDOM as local // expect: LP026
} from 'aura';
import { other as alias } from 'aura';
import { sanitizeDOM as safe } from 'c/helper';
