import('c/phone' /* "@salesforce/client/formFactor": "SMALL" */);
import('c/desktop' /* "@salesforce/client/formFactor":"LARGE" */);
import('c/bad' /* "@salesforce/client/formFactor": "MEDIUM" */); // expect: LP032
import('c/badKey' /* "other": "SMALL" */); // expect: LP032
import('c/note' /* not a hint */); // expect: LP032
import(`c/template` /* "@salesforce/client/formFactor": "SMALL" */); // expect: LP032
import(name /* "invalid": "BAD" */); // expect: LP032, LP032
import('c/one' /* "@salesforce/client/formFactor": "LARGE" */ /* ignored */);
import(/* before */ 'c/before');
import('c/outside'); /* after */
