import { helper as local } from 'ui:helper'; // expect: LP002
import 'a_2:9'; // expect: LP002
import 'c:';
import ':name';
import 'some:bad-name';
import 'a:b:c';
import 'bad-name:ok';
import 'aura';
import 'c/component';
import 'a:b/c';
import 'c:\u00e9';
// import 'ns:helper';
const text = "import 'ns:helper'";
