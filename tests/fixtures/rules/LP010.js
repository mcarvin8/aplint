import 'aura'; // expect: LP010
import {} from 'aura'; // expect: LP010
import main, * as ns from 'aura'; // expect: LP010, LP010
import { other } from 'aura';
import fallback from 'aura/helper';
import { unrelated as createComponent } from 'aura';
