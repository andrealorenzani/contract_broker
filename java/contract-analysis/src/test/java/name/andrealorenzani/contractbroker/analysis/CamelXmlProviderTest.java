// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.analysis;

import static name.andrealorenzani.contractbroker.analysis.AnalysisSupport.call;
import static org.junit.jupiter.api.Assertions.assertEquals;

import name.andrealorenzani.contractbroker.analysis.testing.FixtureProject;
import java.nio.file.Path;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;

/** The provider of an XML route is named on the class that loads its file. */
class CamelXmlProviderTest {
  private static String routes(String id, String host) {
    return "<routes xmlns=\"http://camel.apache.org/schema/spring\"><route id=\"" + id
        + "\"><to uri=\"http://" + host + "/x\"/></route></routes>";
  }

  private static FixtureProject project() {
    return new FixtureProject()
        .resource("imported.xml", routes("imported", "a"))
        .resource("routes/constant.xml", routes("constant", "b"))
        .resource("shared.xml", routes("shared", "c"))
        .resource("nested.xml", routes("nested", "d"))
        .resource("unlinked.xml", routes("unlinked", "e"))
        .resource("plainConstant.xml", routes("plainConstant", "f"))
        .type(
            """
            @ContractProvider(value = "import-provider", severity = ContractProvider.Severity.CRITICAL)
            @ImportResource("classpath:imported.xml")
            @ContractServiceName("billing-alias")
            public class Application {}
            """)
        .type(
            """
            @ContractProvider("constant-provider")
            public class Loader {
              private final org.apache.camel.CamelContext context = null;
              static final String FILE = "classpath*:/routes/constant.xml";
              void load() { context.getName(); }
            }
            """)
        .type(
            """
            @ContractProvider("zeta")
            @ImportResource(locations = {"shared.xml"})
            public class Zeta {}
            """)
        .type(
            """
            @ContractProvider("alpha")
            @ImportResource("shared.xml")
            public class Alpha {}
            """)
        .type(
            """
            @ContractProvider("outer-provider")
            public class Outer {
              @ImportResource("nested.xml")
              static class Inner {}
            }
            """)
        .type(
            """
            public class NoCamel {
              static final String FILE = "plainConstant.xml";
            }
            """);
  }

  // covers: REQ-129
  @Test
  void theLoadingClassNamesTheProviderAndTheNearestOneWins(@TempDir Path directory)
      throws Exception {
    ProjectAnalyzer.Result result =
        ProjectAnalyzer.analyse(
            project().compile(directory), FixtureProject.classpath(), "billing", "1.0.0");
    assertEquals("GET /x -> import-provider", AnalysisSupport.describe(call(result, "imported")));
    assertEquals("CRITICAL", call(result, "imported").severity());
    assertEquals("annotation", call(result, "imported").providerSource());
    assertEquals("GET /x -> constant-provider", AnalysisSupport.describe(call(result, "constant")));
    // Two classes load the file: the first by name that carries an annotation.
    assertEquals("GET /x -> alpha", AnalysisSupport.describe(call(result, "shared")));
    // The loading class has no annotation: the class that encloses it has.
    assertEquals("GET /x -> outer-provider", AnalysisSupport.describe(call(result, "nested")));
  }

  // covers: REQ-129
  @Test
  void theServiceNameAliasWorksUnchanged(@TempDir Path directory) throws Exception {
    ProjectAnalyzer.Result result =
        ProjectAnalyzer.analyse(
            project().compile(directory), FixtureProject.classpath(), "billing", "1.0.0");
    assertEquals("billing-alias", result.alias());
  }

  // covers: REQ-129
  @Test
  void aFileLoadedByNoDecoratedClassHasNoProvider(@TempDir Path directory) throws Exception {
    ProjectAnalyzer.Result result =
        ProjectAnalyzer.analyse(
            project().compile(directory), FixtureProject.classpath(), "billing", "1.0.0");
    assertEquals("GET /x -> null", AnalysisSupport.describe(call(result, "unlinked")));
    // A constant path is a link only in a class that uses Camel.
    assertEquals("GET /x -> null", AnalysisSupport.describe(call(result, "plainConstant")));
    assertEquals(null, call(result, "unlinked").providerSource());
  }
}
