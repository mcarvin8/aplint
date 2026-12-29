import { unstable_loadComponentDefs } from 'aura'; // expect: LP021
import {
    unstable_loadComponentDefs as local // expect: LP021
} from 'aura';
import { other as alias } from 'aura';
import { unstable_loadComponentDefs as safe } from 'c/helper';
