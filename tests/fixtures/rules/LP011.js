import { createComponent } from 'aura'; // expect: LP011
import {
    createComponent as local // expect: LP011
} from 'aura';
import { other as alias } from 'aura';
import { createComponent as safe } from 'c/helper';
import base, { createComponent as make, getModule } from 'aura'; // expect: LP011
import { 'createComponent' as quoted } from 'aura';
import { createComponent as first, createComponent as second } from 'aura'; // expect: LP011, LP011
