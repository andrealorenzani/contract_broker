// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.gradle;

import org.gradle.api.Plugin;
import org.gradle.api.Project;
import org.gradle.api.plugins.JavaPlugin;
import org.gradle.api.provider.ProviderFactory;
import org.gradle.api.tasks.SourceSet;
import org.gradle.api.tasks.SourceSetContainer;
import org.gradle.api.tasks.TaskProvider;

/**
 * The tasks {@code contractBrokerPublish} and {@code contractBrokerVerify} for a project that
 * compiles with the Java plugin (which the Kotlin and Spring Boot plugins use).
 */
public class ContractBrokerPlugin implements Plugin<Project> {
  private static final String PREFIX = "contractbroker.";

  @Override
  public void apply(Project project) {
    ContractBrokerExtension extension =
        project.getExtensions().create("contractBroker", ContractBrokerExtension.class);
    defaults(project, extension);
    project
        .getPlugins()
        .withType(
            JavaPlugin.class,
            java -> {
              register(project, extension, "contractBrokerPublish", PublishTask.class,
                  "Publishes the API contracts of the project to the broker.");
              register(project, extension, "contractBrokerVerify", VerifyTask.class,
                  "Checks the API contracts of the project against the broker.");
            });
  }

  /** Each setting may come from a property of the same name, as with Maven. */
  private static void defaults(Project project, ContractBrokerExtension extension) {
    ProviderFactory providers = project.getProviders();
    extension.getBrokerUrl().convention(providers.gradleProperty(PREFIX + "url"));
    extension
        .getServiceName()
        .convention(providers.gradleProperty(PREFIX + "serviceName").orElse(project.getName()));
    extension.getEnvironment().convention(providers.gradleProperty(PREFIX + "environment"));
    extension
        .getBrokenContract()
        .convention(providers.gradleProperty(PREFIX + "brokenContract").orElse("fail"));
    extension
        .getUnannotatedCall()
        .convention(providers.gradleProperty(PREFIX + "unannotatedCall").orElse("fail"));
    extension
        .getUnresolvedCall()
        .convention(providers.gradleProperty(PREFIX + "unresolvedCall").orElse("fail"));
    extension
        .getUndeclaredProvider()
        .convention(providers.gradleProperty(PREFIX + "undeclaredProvider"));
    extension
        .getUnreachableBroker()
        .convention(providers.gradleProperty(PREFIX + "unreachableBroker").orElse("fail"));
    extension
        .getSkip()
        .convention(
            providers.gradleProperty(PREFIX + "skip").map(Boolean::parseBoolean).orElse(true));
    extension
        .getPublishBranch()
        .convention(providers.gradleProperty(PREFIX + "publishBranch").orElse("main"));
    extension
        .getPublish()
        .convention(
            providers.gradleProperty(PREFIX + "publish").map(Boolean::parseBoolean).orElse(true));
    extension
        .getExternalSwaggerDirectory()
        .convention(providers.gradleProperty(PREFIX + "externalSwaggerDirectory"));
    extension.getBranch().convention(providers.gradleProperty(PREFIX + "branch"));
    extension
        .getTimeoutSeconds()
        .convention(
            providers.gradleProperty(PREFIX + "timeoutSeconds").map(Integer::parseInt).orElse(30));
    extension.getCaCertificate().convention(providers.gradleProperty(PREFIX + "caCertificate"));
  }

  private static <T extends ContractBrokerTask> TaskProvider<T> register(
      Project project,
      ContractBrokerExtension extension,
      String name,
      Class<T> type,
      String description) {
    return project
        .getTasks()
        .register(
            name,
            type,
            task -> {
              task.setGroup("verification");
              task.setDescription(description);
              task.onlyIf("contractbroker.skip is false", t -> !extension.getSkip().get());
              SourceSet main =
                  project
                      .getExtensions()
                      .getByType(SourceSetContainer.class)
                      .getByName(SourceSet.MAIN_SOURCE_SET_NAME);
              // The classes of every language and the resources, with the tasks that make them.
              task.getClasses().from(main.getOutput());
              task.getCompileClasspath().from(main.getCompileClasspath());
              task.getProjectVersion().set(project.getVersion().toString());
              task.getProjectDirectory().set(project.getProjectDir().getAbsolutePath());
              task.getRootDirectory().set(project.getRootDir().getAbsolutePath());
              task.settingsOf(extension);
            });
  }
}
