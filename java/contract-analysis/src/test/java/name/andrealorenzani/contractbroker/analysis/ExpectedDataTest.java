// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.analysis;

import static name.andrealorenzani.contractbroker.analysis.AnalysisSupport.call;
import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

import com.fasterxml.jackson.databind.JsonNode;
import java.nio.file.Path;
import java.util.List;
import name.andrealorenzani.contractbroker.analysis.testing.FixtureProject;
import org.junit.jupiter.api.BeforeAll;
import org.junit.jupiter.api.Test;
import org.junit.jupiter.api.io.TempDir;
import org.objectweb.asm.tree.AnnotationNode;

/** Mandatory input and EXPECTED data, read from the standard annotations and from the library. */
class ExpectedDataTest {
  private static ProjectAnalyzer.Result result;

  @BeforeAll
  static void analyse(@TempDir Path directory) throws Exception {
    FixtureProject project =
        new FixtureProject()
            .type(
                """
                public record Order(
                    @ContractExpected String total,
                    @NotNull String customer,
                    @org.springframework.lang.NonNull String note,
                    String free) {}
                """)
            .type(
                """
                @RestController
                public class OrderController {
                  @PostMapping("/orders")
                  public Order create(@RequestBody Order order) { return order; }
                }
                """)
            .type(
                """
                @ContractProvider("orders")
                public class OrderClient {
                  private final RestTemplate template = new RestTemplate();
                  public Order get() {
                    return template.getForObject("http://orders/orders/1", Order.class);
                  }
                }
                """);
    result = AnalysisSupport.analyse(project, directory);
  }

  // covers: REQ-210
  @Test
  void theProviderFlagsExpectedFieldsAndTheStandardAnnotationsMakeInputMandatory() {
    JsonNode order = result.endpoints().at("/components/schemas/Order");
    assertTrue(order.at("/properties/total/x-contract-expected").asBoolean(), order.toString());
    assertFalse(order.at("/properties/free").has("x-contract-expected"), order.toString());
    // A standard not-null annotation also marks the data EXPECTED.
    assertTrue(order.at("/properties/customer/x-contract-expected").asBoolean(), order.toString());
    assertTrue(order.at("/properties/note/x-contract-expected").asBoolean(), order.toString());
    // @NotNull of Jakarta and @NonNull of Spring make the field mandatory.
    assertEquals(List.of("customer", "note"), names(order.path("required")));
  }

  // covers: REQ-210
  @Test
  void theConsumerFlagsTheDataItNeedsInItsDefinition() {
    JsonNode read = call(result, "get").response();
    assertTrue(read.at("/properties/total/x-contract-expected").asBoolean(), read.toString());
    assertTrue(read.at("/properties/customer/x-contract-expected").asBoolean(), read.toString());
    assertFalse(read.at("/properties/free").has("x-contract-expected"), read.toString());
    assertEquals(List.of("customer", "note"), names(read.path("required")));
  }

  // covers: REQ-210
  @Test
  void everyStandardNotNullOfTheFixedListIsRead() {
    for (String type :
        List.of(
            "jakarta/validation/constraints/NotNull", "javax/validation/constraints/NotNull",
            "jakarta/validation/constraints/NotBlank", "javax/validation/constraints/NotEmpty",
            "org/jetbrains/annotations/NotNull", "org/springframework/lang/NonNull",
            "javax/annotation/Nonnull")) {
      assertTrue(SchemaBuilder.isRequiredConstraint(new AnnotationNode("L" + type + ";")), type);
    }
    assertFalse(
        SchemaBuilder.isRequiredConstraint(new AnnotationNode("Ljavax/annotation/Nullable;")));
  }

  private static List<String> names(JsonNode array) {
    return java.util.stream.StreamSupport.stream(array.spliterator(), false)
        .map(JsonNode::asText)
        .toList();
  }
}
