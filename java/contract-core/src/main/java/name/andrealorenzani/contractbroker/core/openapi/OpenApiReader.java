// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.core.openapi;

import com.fasterxml.jackson.core.JsonProcessingException;
import com.fasterxml.jackson.databind.JsonNode;
import com.fasterxml.jackson.databind.node.ObjectNode;
import com.fasterxml.jackson.dataformat.yaml.YAMLFactory;
import com.fasterxml.jackson.dataformat.yaml.YAMLMapper;
import io.swagger.parser.util.SwaggerDeserializationResult;
import io.swagger.parser.util.SwaggerDeserializer;
import io.swagger.v3.parser.OpenAPIV3Parser;
import io.swagger.v3.parser.converter.SwaggerConverter;
import io.swagger.v3.parser.core.models.ParseOptions;
import io.swagger.v3.parser.core.models.SwaggerParseResult;
import name.andrealorenzani.contractbroker.core.Json;
import java.io.IOException;
import java.util.ArrayList;
import java.util.List;
import org.yaml.snakeyaml.LoaderOptions;

/**
 * Reads an external API file: OpenAPI 3.x or Swagger 2.0, JSON or YAML, decided by its content.
 * Swagger 2.0 is converted to OpenAPI 3. Nothing outside the file is ever read: references are not
 * resolved, and YAML becomes a generic tree without creating objects.
 */
public final class OpenApiReader {
  /** Largest accepted file. */
  public static final int MAX_BYTES = 10 * 1024 * 1024;

  private static final YAMLMapper YAML = yamlMapper();

  private OpenApiReader() {}

  /** An OpenAPI 3.x document, with what the reader has to tell about it. */
  public record Result(ObjectNode document, List<String> warnings) {}

  private static YAMLMapper yamlMapper() {
    LoaderOptions options = new LoaderOptions();
    options.setCodePointLimit(MAX_BYTES);
    return new YAMLMapper(YAMLFactory.builder().loaderOptions(options).build());
  }

  /** Reads the content of a file. */
  public static Result read(byte[] content) throws ContractFormatException {
    if (content.length > MAX_BYTES) {
      throw new ContractFormatException("the file is larger than 10 MiB");
    }
    JsonNode tree = parse(content);
    if (!(tree instanceof ObjectNode document)) {
      throw new ContractFormatException("unknown format: not an OpenAPI or Swagger document");
    }
    if (document.path("swagger").asText("").startsWith("2")) {
      return convert(document);
    }
    if (document.path("openapi").asText("").startsWith("3.")) {
      return validate(document);
    }
    throw new ContractFormatException(
        "unknown format: expected 'openapi: 3.x' or 'swagger: \"2.0\"'");
  }

  private static JsonNode parse(byte[] content) throws ContractFormatException {
    try {
      try {
        return Json.mapper().readTree(content);
      } catch (JsonProcessingException notJson) {
        return YAML.readTree(content);
      }
    } catch (IOException e) {
      throw new ContractFormatException("the file is neither valid JSON nor valid YAML", e);
    }
  }

  private static Result validate(ObjectNode document) throws ContractFormatException {
    ParseOptions options = new ParseOptions();
    options.setResolve(false);
    SwaggerParseResult result =
        new OpenAPIV3Parser().readContents(document.toString(), null, options);
    if (result.getOpenAPI() == null) {
      throw new ContractFormatException(
          "invalid OpenAPI document: " + String.join("; ", messages(result.getMessages())));
    }
    return new Result(document, messages(result.getMessages()));
  }

  private static Result convert(ObjectNode swagger) throws ContractFormatException {
    SwaggerDeserializationResult source =
        new SwaggerDeserializer().deserialize(swagger);
    if (source.getSwagger() == null || !swagger.path("info").isObject()) {
      throw new ContractFormatException(
          "invalid Swagger 2.0 document: " + String.join("; ", messages(source.getMessages())));
    }
    SwaggerParseResult result;
    try {
      result = new SwaggerConverter().convert(source);
    } catch (RuntimeException e) {
      // The converter fails with unchecked exceptions on documents it cannot translate.
      throw new ContractFormatException("the Swagger 2.0 document cannot be converted", e);
    }
    if (result.getOpenAPI() == null) {
      throw new ContractFormatException(
          "the Swagger 2.0 document cannot be converted: "
              + String.join("; ", messages(result.getMessages())));
    }
    JsonNode converted;
    try {
      converted = Json.mapper().readTree(write(result));
    } catch (JsonProcessingException e) {
      throw new ContractFormatException("the converted document cannot be written", e);
    }
    List<String> warnings = new ArrayList<>();
    warnings.add(
        "Swagger 2.0 was converted to OpenAPI 3: types or names may differ; references to "
            + "#/definitions/ now point to #/components/schemas/");
    if (contains(swagger, "type", "file")) {
      warnings.add("parameters of type 'file' became binary strings in a request body");
    }
    if (contains(swagger, "collectionFormat", null)) {
      warnings.add("'collectionFormat' became a parameter style");
    }
    warnings.addAll(messages(source.getMessages()));
    warnings.addAll(messages(result.getMessages()));
    return new Result((ObjectNode) converted, warnings);
  }

  private static String write(SwaggerParseResult result) throws JsonProcessingException {
    return io.swagger.v3.core.util.Json.mapper().writeValueAsString(result.getOpenAPI());
  }

  private static boolean contains(JsonNode node, String field, String value) {
    JsonNode found = node.get(field);
    if (found != null && (value == null || value.equals(found.asText()))) {
      return true;
    }
    for (JsonNode child : node) {
      if (contains(child, field, value)) {
        return true;
      }
    }
    return false;
  }

  private static List<String> messages(List<String> messages) {
    return messages == null ? List.of() : messages;
  }
}
