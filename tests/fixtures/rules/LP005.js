import 'c/legacy'; // expect: LP005
export { helper } from 'c/legacy'; // expect: LP005
export * from 'c/legacy'; // expect: LP005
import 'c/legacyExtra';
const lazy = import('c/legacy');
