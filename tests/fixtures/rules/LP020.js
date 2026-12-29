import { isExternalDefinition } from 'aura'; // expect: LP020
import {
    isExternalDefinition as local // expect: LP020
} from 'aura';
import { other as alias } from 'aura';
import { isExternalDefinition as safe } from 'c/helper';
