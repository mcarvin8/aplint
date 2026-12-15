// PMD: High cost performance getGlobalDescribe in loop (correct code) #4675 (0)
public class Foo1 {
    public void testGetGlobalDescribe() {
        Map<String, Schema.SObjectField> fieldMap = Schema.getGlobalDescribe().get(objectName).getDescribe().fields.getMap();
        Set<String> fieldNameSet = new Set<String> {'Id'};
        for (String fieldNameOrDefaultValue : fieldNameOrDefaultValueList) {
            if (fieldMap.containsKey(fieldNameOrDefaultValue.trim())) {
                fieldNameSet.add(fieldNameOrDefaultValue);
            }
        }
    }
}
// PMD: High cost performance getGlobalDescribe in loop #4675 (1)
public class Foo2 {
    public void testGetGlobalDescribe() {
        Set<String> fieldNameSet = new Set<String> {'Id'};
        for (String fieldNameOrDefaultValue : fieldNameOrDefaultValueList) {
            if (Schema.getGlobalDescribe().get(objectName).getDescribe().fields.getMap().containsKey(fieldNameOrDefaultValue.trim() )) {  // expect: AL505
                fieldNameSet.add(fieldNameOrDefaultValue);
            }
        }
    }
}
// PMD: High cost performance getGlobalDescribe in loop - fully qualified #4675 (1)
public class Foo3 {
    public void testGetGlobalDescribe() {
        Set<String> fieldNameSet = new Set<String> {'Id'};
        for (String fieldNameOrDefaultValue : fieldNameOrDefaultValueList) {
            if (System.Schema.getGlobalDescribe().get(objectName).getDescribe().fields.getMap().containsKey(fieldNameOrDefaultValue.trim() )) {  // expect: AL505
                fieldNameSet.add(fieldNameOrDefaultValue);
            }
        }
    }
}
// PMD: High cost performance describeSObjects in loop (correct code) #4675 (0)
public class Foo4 {
    public void testDescribeSObjects() {
        Map<String, Schema.SObjectField> fieldMap = Schema.describeSObjects(new List<String> { 'Account' })[0].fields.getMap();
        Set<String> fieldNameSet = new Set<String> {'Id'};
        for (String fieldNameOrDefaultValue : fieldNameOrDefaultValueList) {
            if (fieldMap.containsKey(fieldNameOrDefaultValue.trim())) {
                fieldNameSet.add(fieldNameOrDefaultValue);
            }
        }
    }
}
// PMD: High cost performance describeSObjects in loop #4675 (1)
public class Foo5 {
    public void testDescribeSObjects() {
        String sObjectType = 'Account';
        Set<String> fieldNameSet = new Set<String> {'Id'};
        for (String fieldNameOrDefaultValue : fieldNameOrDefaultValueList) {
            if (Schema.describeSObjects(new List<String> { sObjectType })[0].fields.getMap().containsKey(fieldNameOrDefaultValue.trim())) {  // expect: AL505
                fieldNameSet.add(fieldNameOrDefaultValue);
            }
        }
    }
}
// PMD: High cost performance describeSObjects in loop with SObjectDescribeOptions #4675 (1)
public class Foo6 {
    public void testDescribeSObjects() {
        String sObjectType = 'Account';
        Set<String> fieldNameSet = new Set<String> {'Id'};
        for (String fieldNameOrDefaultValue : fieldNameOrDefaultValueList) {
            if (Schema.describeSObjects(new List<String> { sObjectType }, SObjectDescribeOptions.FULL)[0].fields.getMap().containsKey(fieldNameOrDefaultValue.trim())) {  // expect: AL505
                fieldNameSet.add(fieldNameOrDefaultValue);
            }
        }
    }
}
// PMD: High cost performance describeSObjects in loop - fully qualified #4675 (1)
public class Foo7 {
    public void testDescribeSObjects() {
        String sObjectType = 'Account';
        Set<String> fieldNameSet = new Set<String> {'Id'};
        for (String fieldNameOrDefaultValue : fieldNameOrDefaultValueList) {
            if (System.Schema.describeSObjects(new List<String> { sObjectType })[0].fields.getMap().containsKey(fieldNameOrDefaultValue.trim())) {  // expect: AL505
                fieldNameSet.add(fieldNameOrDefaultValue);
            }
        }
    }
}
// PMD: #5139 [apex] OperationWithHighCostInLoop not firing in triggers (1)
trigger AccountTrigger on Account (before insert, before update) {
    integer i = 0;
    for (i = 0; i <15; i++) {
        SObjectType token = Schema.getGlobalDescribe().get('Account');  // expect: AL505
    }
}
