// PMD: Failure: Class with @InvocableVariable and only a parameterized constructor (1)
        public class FlowInput {  // expect: AL415
            @InvocableVariable
            public String recordId;
            public FlowInput(String recordId) {
                this.recordId = recordId;
            }
        }
// PMD: Pass: Class with @InvocableVariable using implicit default constructor (0)
        public class FlowInput {
            @InvocableVariable
            public String recordId;
        }
// PMD: Pass: Class with @InvocableVariable and explicit no-arg constructor alongside parameterized constructor (0)
        public class FlowInput {
            @InvocableVariable
            public String recordId;
            public FlowInput() {}
            public FlowInput(String recordId) {
                this.recordId = recordId;
            }
        }
// PMD: Failure: Class with global @InvocableVariable but private no-arg constructor (1)
        global class FlowInput {  // expect: AL415
            @InvocableVariable
            global String recordId;
            private FlowInput() {}
            public FlowInput(String recordId) {
                this.recordId = recordId;
            }
        }
// PMD: Pass: Normal class with a parameterized constructor but no @InvocableVariable annotations (0)
        public class RegularClass {
            public String name;
            public RegularClass(String name) {
                this.name = name;
            }
        }
// Extra case, checked against PMD 7.30.0.
public class Q4 {  // expect: AL415
    @InvocableVariable public String recordId { get; set; }
    private Q4() {}
    public Q4(String s) {}
    public class Inner {  // expect: AL415
        @InvocableVariable public String x;
        Inner(Integer y) {}
    }
}
// Extra case, checked against PMD 7.30.0.
global class Q5 {  // expect: AL415
    @InvocableVariable global String recordId;
    public Q5() {}
    public Q5(String s) {}
}
// Extra case, checked against PMD 7.30.0.
public class Q6 {
    @InvocableVariable public String recordId;
    Q6() {}
    Q6(String s) {}
}
