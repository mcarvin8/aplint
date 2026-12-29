import { renderComponent } from 'aura'; // expect: LP025
import {
    renderComponent as local // expect: LP025
} from 'aura';
import { other as alias } from 'aura';
import { renderComponent as safe } from 'c/helper';
