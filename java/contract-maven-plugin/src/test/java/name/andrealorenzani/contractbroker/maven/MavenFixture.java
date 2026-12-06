// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.maven;

import name.andrealorenzani.contractbroker.analysis.testing.FixtureProject;
import java.io.File;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Properties;
import java.util.Set;
import org.apache.maven.artifact.Artifact;
import org.apache.maven.artifact.DefaultArtifact;
import org.apache.maven.artifact.handler.DefaultArtifactHandler;
import org.apache.maven.execution.DefaultMavenExecutionRequest;
import org.apache.maven.execution.DefaultMavenExecutionResult;
import org.apache.maven.execution.MavenExecutionRequest;
import org.apache.maven.execution.MavenSession;
import org.apache.maven.model.Build;
import org.apache.maven.model.Model;
import org.apache.maven.plugin.logging.SystemStreamLog;
import org.apache.maven.project.MavenProject;
import org.eclipse.aether.RepositorySystemSession;

/** A Maven project and session built in memory around a compiled fixture, and goals on them. */
final class MavenFixture {
  /** Keeps the messages of a goal. */
  static final class Messages extends SystemStreamLog {
    final List<String> lines = new ArrayList<>();

    @Override
    public void debug(CharSequence content) {
      lines.add("DEBUG " + content);
    }

    @Override
    public void info(CharSequence content) {
      lines.add("INFO " + content);
    }

    @Override
    public void warn(CharSequence content) {
      lines.add("WARN " + content);
    }

    @Override
    public void error(CharSequence content) {
      lines.add("ERROR " + content);
    }

    String text() {
      return String.join("\n", lines);
    }
  }

  static final class Project extends MavenProject {
    List<String> classpath = new ArrayList<>();

    Project(Model model) {
      super(model);
    }

    @Override
    public List<String> getCompileClasspathElements() {
      return classpath;
    }
  }

  final Project project;
  final Properties userProperties = new Properties();
  final Messages log = new Messages();

  MavenFixture(Path basedir, Path classes) {
    Model model = new Model();
    model.setGroupId("fixture");
    model.setArtifactId("billing");
    model.setVersion("1.0.0-SNAPSHOT");
    Build build = new Build();
    build.setOutputDirectory(classes.toString());
    model.setBuild(build);
    project = new Project(model);
    project.setOriginalModel(model.clone());
    project.setFile(new File(basedir.toFile(), "pom.xml"));
    project.classpath.add(classes.toString());
    FixtureProject.classpath().forEach(p -> project.classpath.add(p.toString()));
    springBoot("3.5.0");
  }

  void springBoot(String version) {
    Artifact artifact =
        new DefaultArtifact(
            "org.springframework.boot", "spring-boot", version, "compile", "jar", null,
            new DefaultArtifactHandler("jar"));
    project.setArtifacts(Set.of(artifact));
  }

  /** The resolved dependencies of the project, given as {@code group:artifact:version}. */
  void artifacts(String... coordinates) {
    Set<Artifact> all = new java.util.LinkedHashSet<>();
    for (String coordinate : coordinates) {
      String[] part = coordinate.split(":");
      all.add(
          new DefaultArtifact(
              part[0], part[1], part[2], "compile", "jar", null,
              new DefaultArtifactHandler("jar")));
    }
    project.setArtifacts(all);
  }

  @SuppressWarnings("deprecation")
  <T extends AbstractContractMojo> T goal(T mojo, String brokerUrl) {
    MavenExecutionRequest request = new DefaultMavenExecutionRequest();
    request.setUserProperties(userProperties);
    mojo.project = project;
    mojo.session =
        new MavenSession(
            null, (RepositorySystemSession) null, request, new DefaultMavenExecutionResult());
    mojo.brokerUrl = brokerUrl;
    mojo.serviceName = "billing";
    mojo.environment = "test";
    mojo.publishBranch = "main";
    mojo.currentBranch = "main";
    mojo.publish = true;
    mojo.timeoutSeconds = 5;
    mojo.environmentVariables = name -> name.equals("CONTRACTBROKER_TOKEN") ? "cbt_env" : null;
    mojo.setLog(log);
    return mojo;
  }

  /** The fixture project of a billing service. */
  static FixtureProject billing() {
    return new FixtureProject()
        .resource("application.properties", "orders.url=http://orders:8080\n")
        .type("public record Invoice(long id, BigDecimal total) {}")
        .type("public record Order(long id, String state) {}")
        .type(
            """
            @RestController
            public class InvoiceController {
              @GetMapping("/invoices/{id}")
              public Invoice invoice(@PathVariable long id) { return null; }
            }
            """)
        .type(
            """
            public class Gateways {
              private final RestClient orders;
              private final RestTemplate template = new RestTemplate();

              public Gateways(@Value("${orders.url}") String url) {
                this.orders = RestClient.create(url);
              }

              @ContractProvider("orders")
              public Order order(long id) {
                return orders.get().uri("/orders/{id}", id).retrieve().body(Order.class);
              }

              @ContractProvider("ghost")
              public void ghost() { orders.delete().uri("/ghost").retrieve().toBodilessEntity(); }

              @ContractProvider(value = "payments", external = true)
              public void pay() { template.postForObject("https://pay/charges", null, String.class); }

              @ContractProvider("mail")
              public void mail() { template.delete("https://mail/queue"); }

              public void anonymous() { template.delete("https://who/knows"); }

              public void computed(String url) { template.delete(url); }
            }
            """);
  }
}
