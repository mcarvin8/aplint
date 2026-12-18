import java.nio.file.Path;
import net.sourceforge.pmd.PMDConfiguration;
import net.sourceforge.pmd.PmdAnalysis;

// Run only the libraries bundled with Salesforce's PMD engine.
public final class AppExchange {
    public static void main(String[] args) {
        var config = new PMDConfiguration();
        config.addRuleSet("sfca/rulesets/AppExchange_apex.xml");
        config.addInputPath(Path.of(args[0]));
        config.setReportFormat("json");
        try (var analysis = PmdAnalysis.create(config)) {
            analysis.performAnalysis();
        }
    }
}
