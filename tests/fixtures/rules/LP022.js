import 'aura-instrumentation'; // expect: LP022
import {} from 'aura-instrumentation'; // expect: LP022
import main, * as ns from 'aura-instrumentation'; // expect: LP022, LP022
import { other } from 'aura-instrumentation';
import fallback from 'aura-instrumentation/helper';
