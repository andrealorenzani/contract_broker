// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package name.andrealorenzani.contractbroker.gradle.flutter;

import java.io.File;
import java.util.List;
import java.util.concurrent.Callable;
import org.gradle.api.Plugin;
import org.gradle.api.Project;
import org.gradle.api.provider.Provider;
import org.gradle.api.provider.ProviderFactory;
import org.gradle.api.tasks.TaskProvider;

/**
 * The contract checks of a Flutter app in its Android build. Applied to the app module ({@code
 * android/app}), it adds {@code contractBrokerVerify}, which runs before {@code test}, and {@code
 * contractBrokerPublish}; after a successful {@code assembleRelease} the app is published by {@code
 * contractBrokerPublishRelease}. All the work is done by the Dart command line {@code
 * contract_broker_flutter}.
 */
public class ContractBrokerFlutterPlugin implements Plugin<Project> {
  private static final String PREFIX = "contractbroker.";
  private static final String RELEASE = "assembleRelease";

  @Override
  public void apply(Project project) {
    ContractBrokerFlutterExtension extension =
        project
            .getExtensions()
            .create("contractBrokerFlutter", ContractBrokerFlutterExtension.class);
    ProviderFactory providers = project.getProviders();
    extension.getBroker().convention(providers.gradleProperty(PREFIX + "url"));
    extension.getEnvironment().convention(providers.gradleProperty(PREFIX + "environment"));
    extension.getMode().convention(providers.gradleProperty(PREFIX + "mode"));
    extension.getCurrentBranch().convention(providers.gradleProperty(PREFIX + "branch"));
    extension.getDartExecutable().convention(providers.gradleProperty(PREFIX + "dart"));
    extension
        .getAutomatic()
        .convention(
            providers.gradleProperty(PREFIX + "automatic").map(Boolean::parseBoolean).orElse(true));

    extension
        .getSkip()
        .convention(
            providers.gradleProperty(PREFIX + "skip").map(Boolean::parseBoolean).orElse(true));

    TaskProvider<FlutterContractTask> verify =
        register(project, extension, "contractBrokerVerify", "verify",
            "Checks the calls of the app against the services it calls.");
    register(project, extension, "contractBrokerPublish", "publish",
        "Publishes the calls of the app to the broker.");
    TaskProvider<FlutterContractTask> release =
        register(project, extension, "contractBrokerPublishRelease", "publish",
            "Publishes the calls of the app after a release build.");
    // Depending on the release build keeps a failed one from being published.
    release.configure(task -> task.dependsOn(RELEASE));

    // Asked when the task graph is made, after the build script has set the extension.
    Provider<Boolean> automatic = extension.getAutomatic();
    Provider<Boolean> skip = extension.getSkip();
    Callable<Object> before = () -> automatic.get() && !skip.get() ? verify : List.of();
    Callable<Object> after = () -> automatic.get() && !skip.get() ? release : List.of();
    project
        .getTasks()
        .configureEach(
            task -> {
              // The tasks of the Android plugin may be added later than this plugin.
              if (task.getName().equals("test")) {
                task.dependsOn(before);
              } else if (task.getName().equals(RELEASE)) {
                task.finalizedBy(after);
              }
            });
  }

  private static TaskProvider<FlutterContractTask> register(
      Project project,
      ContractBrokerFlutterExtension extension,
      String name,
      String command,
      String description) {
    File projectDirectory = project.getProjectDir();
    File localProperties = new File(project.getRootDir(), "local.properties");
    return project
        .getTasks()
        .register(
            name,
            FlutterContractTask.class,
            task -> {
              task.setGroup("verification");
              task.setDescription(description);
              task.onlyIf("contractbroker.skip is false", t -> !extension.getSkip().get());
              task.getCommand().set(command);
              task.getStartDirectory().set(projectDirectory.getAbsolutePath());
              task.getLocalProperties().set(localProperties.getAbsolutePath());
              task.getBroker().set(extension.getBroker());
              task.getEnvironment().set(extension.getEnvironment());
              task.getMode().set(extension.getMode());
              task.getCurrentBranch().set(extension.getCurrentBranch());
              task.getDartExecutable().set(extension.getDartExecutable());
            });
  }
}
