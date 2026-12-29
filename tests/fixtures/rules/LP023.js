import 'aura-storage'; // expect: LP023
import {} from 'aura-storage'; // expect: LP023
import main, * as ns from 'aura-storage'; // expect: LP023, LP023
import { other } from 'aura-storage';
import fallback from 'aura-storage/helper';
