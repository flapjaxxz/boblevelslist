import {
  generateDemon,
  embedVideo,
  generatePlayer,
} from "/static/demonlist/js/modules/demonlist.js";
import {
  FilteredPaginator,
  Viewer,
  setupFormDialogEditor,
  PaginatorEditorBackend,
  rangeOverflow,
  rangeUnderflow,
  badInput,
  stepMismatch,
  valueMissing,
  typeMismatch,
  del,
  put,
  get,
  displayError,
  Form,
  post,
  setupEditorDialog,
  FormDialog,
} from "/static/core/js/modules/form.js";
import { loadResource, tr } from "/static/core/js/modules/localization.js";

export let demonManager;

export class DemonManager extends FilteredPaginator {
  constructor() {
    super("demon-pagination", generateDemon, "name_contains");

    this.output = new Viewer(
      this.html.parentNode.getElementsByClassName("viewer-content")[0],
      this
    );

    this.retrievalEndpoint = "/api/v2/demons/";

    this._id = document.getElementById("demon-demon-id");
    this._name = document.getElementById("demon-demon-name");

    this._video = document.getElementById("demon-video");
    this._video_link = document.getElementById("demon-video-link");

    this._thumbnail_link = document.getElementById("demon-thumbnail-link");

    this._position = document.getElementById("demon-position");
    this._requirement = document.getElementById("demon-requirement");
    this._level_id = document.getElementById("demon-level-id");

    this._verifier = document.getElementById("demon-verifier");
    this._publisher = document.getElementById("demon-publisher");

    this._creators = document.getElementById("demon-creators");

    let videoForm = setupFormDialogEditor(
      new PaginatorEditorBackend(this, false),
      "demon-video-dialog",
      "demon-video-pen",
      this.output
    );

    let thumbnailForm = setupFormDialogEditor(
      new PaginatorEditorBackend(this, false),
      "demon-thumbnail-dialog",
      "demon-thumbnail-pen",
      this.output
    );

    thumbnailForm.addValidators({
      "demon-thumbnail-edit": {
        [tr("demonlist", "demon", "demon-thumbnail.validator-typemismatch")]:
          typeMismatch,
        [tr("demonlist", "demon", "demon-thumbnail.validator-valuemissing")]:
          valueMissing,
      },
    });

    for (let errorCode of [42222, 42223, 42224, 42225]) {
      videoForm.addErrorOverride(errorCode, "demon-video-edit");
    }

    let requirementForm = setupFormDialogEditor(
      new PaginatorEditorBackend(this, false),
      "demon-requirement-dialog",
      "demon-requirement-pen",
      this.output
    );

    requirementForm.addValidators({
      "demon-requirement-edit": {
        [tr("demonlist", "demon", "demon-requirement.validator-underflow")]:
          rangeUnderflow,
        [tr("demonlist", "demon", "demon-requirement.validator-rangeoverflow")]:
          rangeOverflow,
        [tr("demonlist", "demon", "demon-requirement.validator-badinput")]:
          badInput,
        [tr("demonlist", "demon", "demon-requirement.validator-stepmismatch")]:
          stepMismatch,
        [tr("demonlist", "demon", "demon-requirement.validator-valuemissing")]:
          valueMissing,
      },
    });

    requirementForm.addErrorOverride(42212, "demon-requirement-edit");

    let levelIdForm = setupFormDialogEditor(
      new PaginatorEditorBackend(this, false),
      "demon-level-id-dialog",
      "demon-level-id-pen",
      this.output
    );

    levelIdForm.addValidators({
      "demon-level-id-edit": {
        [tr("demonlist", "demon", "demon-id.validator-rangeunderflow")]:
          rangeUnderflow,
        [tr("demonlist", "demon", "demon-id.validator-valuemissing")]:
          valueMissing,
        [tr("demonlist", "demon", "demon-id.validator-badinput")]: badInput,
        [tr("demonlist", "demon", "demon-id.validator-stepmismatch")]:
          stepMismatch,
      },
    });

    // 42235: not a valid (positive) level id, 42236: another demon already uses this level id
    levelIdForm.addErrorOverride(42235, "demon-level-id-edit");
    levelIdForm.addErrorOverride(42236, "demon-level-id-edit");

    // Copies the demon over to the Layout+ list. Only rendered for list moderators, in the main list's demon manager
    let layoutButton = document.getElementById("demon-layout-button");

    if (layoutButton) {
      layoutButton.addEventListener("click", () => {
        let demon = this.currentObject;

        if (!demon) {
          return;
        }

        if (
          !window.confirm(
            demon.name + ": " + tr("demonlist", "demon", "demon-layout-confirm")
          )
        ) {
          return;
        }

        post("/api/v2/demons/" + demon.id + "/layout/", {}, {})
          .then(() => {
            this.output.setSuccess(
              tr("demonlist", "demon", "demon-layout-success")
            );
          })
          .catch(displayError(this.output));
      });
    }

    // Only rendered for list administrators
    let deleteButton = document.getElementById("demon-delete-button");

    if (deleteButton) {
      deleteButton.addEventListener("click", () => {
        let demon = this.currentObject;

        if (!demon) {
          return;
        }

        if (
          !window.confirm(
            demon.name +
              ": " +
              tr("demonlist", "demon", "demon-delete-confirm")
          )
        ) {
          return;
        }

        del("/api/v2/demons/" + demon.id + "/")
          .then(() => {
            this.output.hideContent();
            this.refresh();
          })
          .catch(displayError(this.output));
      });
    }

    let positionForm = setupFormDialogEditor(
      new PaginatorEditorBackend(this, true),
      "demon-position-dialog",
      "demon-position-pen",
      this.output
    );

    positionForm.addValidators({
      "demon-position-edit": {
        [tr("demonlist", "demon", "demon-position.validator-rangeunderflow")]:
          rangeUnderflow,
        [tr("demonlist", "demon", "demon-position.validator-badinput")]:
          badInput,
        [tr("demonlist", "demon", "demon-position.validator-stepmismatch")]:
          stepMismatch,
        [tr("demonlist", "demon", "demon-position.validator-valuemissing")]:
          valueMissing,
      },
    });

    positionForm.addErrorOverride(42213, "demon-position-edit");

    let nameForm = setupFormDialogEditor(
      new PaginatorEditorBackend(this, true),
      "demon-name-dialog",
      "demon-name-pen",
      this.output
    );

    nameForm.addValidators({
      "demon-name-edit": {
        [tr("demonlist", "demon", "demon-name.validator-valuemissing")]:
          valueMissing,
      },
    });
    setupEditorDialog(
      new FormDialog("demon-verifier-dialog"),
      "demon-verifier-pen",
      new PaginatorEditorBackend(this, true),
      this.output
    );
    setupEditorDialog(
      new FormDialog("demon-publisher-dialog"),
      "demon-publisher-pen",
      new PaginatorEditorBackend(this, true),
      this.output
    );
  }

  onReceive(response) {
    super.onReceive(response);

    if (response.status == 204) {
      return;
    }

    this._id.innerText = this.currentObject.id;
    this._name.innerText = this.currentObject.name;
    this._position.innerText = this.currentObject.position;
    this._requirement.innerText = this.currentObject.requirement;
    this._level_id.innerText =
      this.currentObject.level_id === null || this.currentObject.level_id === undefined
        ? "\u2014"
        : this.currentObject.level_id;

    var embeddedVideo = embedVideo(this.currentObject.video);

    if (embeddedVideo !== undefined) {
      this._video.style.display = "block";
      this._video_link.style.display = "initial";
      this._video.src = embeddedVideo;
    } else {
      this._video.style.display = "none";
    }

    if (this.currentObject.video) {
      this._video_link.href = this.currentObject.video;
      this._video_link.innerText = this.currentObject.video;
    } else {
      this._video_link.style.display = "none";
    }

    this._thumbnail_link.href = this.currentObject.thumbnail;
    this._thumbnail_link.innerText = this.currentObject.thumbnail;

    this._publisher.innerText =
      this.currentObject.publisher.name +
      " (" +
      this.currentObject.publisher.id +
      ")";
    this._verifier.innerText =
      this.currentObject.verifier.name +
      " (" +
      this.currentObject.verifier.id +
      ")";

    while (this._creators.lastChild) {
      this._creators.removeChild(this._creators.lastChild);
    }

    for (let creator of this.currentObject.creators) {
      this.addCreator(creator);
    }
  }

  addCreator(creator) {
    let html = insertCreatorInto(creator, this._creators);
    html.children[0].addEventListener("click", () => {
      del(
        "/api/v2/demons/" +
          this.currentObject.id +
          "/creators/" +
          creator.id +
          "/"
      )
        .then(() => {
          this._creators.removeChild(html);
          this.output.setSuccess("owo uwu owo");
        })
        .catch(displayError(this.output));
    });
  }
}

function insertCreatorInto(creator, container) {
  let html = createCreatorHtml(creator);
  if (container.children.length == 0) {
    // trailing comma
    html.removeChild(html.lastChild);
  }

  container.prepend(html);
  return html;
}

function createCreatorHtml(creator) {
  let span = document.createElement("span");

  span.style.display = "inline-block"; // Prevent line breaks in the middle of a creator, especially between the 'x' and the name

  let i = document.createElement("i");

  i.innerText = creator.name;

  if (creator.id) {
    i.innerText += " (" + creator.id + ")";
  }

  let closeX = document.createElement("i");

  closeX.classList.add("fa");
  closeX.classList.add("fa-times");
  closeX.classList.add("hover");
  closeX.classList.add("fa-lg");

  closeX.style.margin = "3px";

  span.appendChild(closeX);
  span.appendChild(i);
  span.appendChild(document.createTextNode(", "));

  return span;
}

function setupDemonAdditionForm() {
  let form = new Form(document.getElementById("demon-submission-form"));
  form.addValidators({
    "demon-add-name": {
      [tr("demonlist", "demon", "demon-name.validator-valuemissing")]:
        valueMissing,
    },
    "demon-add-level-id": {
      [tr("demonlist", "demon", "demon-id.validator-rangeunderflow")]:
        rangeUnderflow,
    },
    "demon-add-position": {
      [tr("demonlist", "demon", "demon-position.validator-valuemissing")]:
        valueMissing,
      [tr("demonlist", "demon", "demon-position.validator-rangeunderflow")]:
        rangeUnderflow,
      [tr("demonlist", "demon", "demon-position.validator-badinput")]: badInput,
      [tr("demonlist", "demon", "demon-position.validator-stepmismatch")]:
        stepMismatch,
    },
    "demon-add-requirement": {
      [tr("demonlist", "demon", "demon-requirement.validator-valuemissing")]:
        valueMissing,
      [tr("demonlist", "demon", "demon-requirement.validator-rangeunderflow")]:
        rangeUnderflow,
      [tr("demonlist", "demon", "demon-requirement.validator-overflow")]:
        rangeOverflow,
      [tr("demonlist", "demon", "demon-requirement.validator-badinput")]:
        badInput,
      [tr("demonlist", "demon", "demon-requirement.validator-stepmismatch")]:
        stepMismatch,
    },
    "demon-add-requirement": {
      [tr("demonlist", "demon", "demon-requirement.validator-valuemissing")]:
        valueMissing,
      [tr("demonlist", "demon", "demon-requirement.validator-rangeunderflow")]:
        rangeUnderflow,
      [tr("demonlist", "demon", "demon-requirement.validator-rangeoverflow")]:
        rangeOverflow,
      [tr("demonlist", "demon", "demon-requirement.validator-badinput")]:
        badInput,
      [tr("demonlist", "demon", "demon-requirement.validator-stepmismatch")]:
        stepMismatch,
    },
    "demon-add-verifier": {
      [tr("demonlist", "demon", "demon-verifier.validator-valuemissing")]:
        valueMissing,
    },
    "demon-add-publisher": {
      [tr("demonlist", "demon", "demon-publisher.validator-valuemissing")]:
        valueMissing,
    },
    "demon-add-video": {
      [tr("demonlist", "demon", "demon-video.validator-typemismatch")]:
        typeMismatch,
    },
  });

  form.creators = [];

  form.onSubmit(() => {
    let data = form.serialize();

    data["creators"] = form.creators;

    post("/api/v2/demons/", {}, data)
      .then(() => {
        form.setSuccess("Successfully added demon!");
        demonManager.refresh();
        form.clear();
      })
      .catch(displayError(form));
  });

  return form;
}

export function initialize() {
  demonManager = new DemonManager();
  demonManager.initialize();

  let addDemonForm = setupDemonAdditionForm();

  setupListBracketsForm();

  let creatorFormDialog = new FormDialog("demon-add-creator-dialog");
  let dialogCreators = document.getElementById("demon-add-creators");

  let button1 = document.getElementById("demon-add-creator-pen");
  let button2 = document.getElementById("add-demon-add-creator-pen");

  button1.addEventListener("click", () => {
    creatorFormDialog.submissionPredicateFactory = (data) => {
      return post(
        "/api/v2/demons/" + demonManager.currentObject.id + "/creators/",
        {},
        data
      )
        .then((response) => {
          let location = response.headers["location"];

          demonManager.addCreator({
            name: data.creator,
            id: location.substring(
              location.lastIndexOf("/", location.length - 2) + 1,
              location.length - 1
            ),
          });

          demonManager.output.setSuccess(
            tr("demon-creator-dialog.edit-success")
          );
        })
        .catch((response) => {
          displayError(creatorFormDialog.form)(response);
          throw response;
        });
    };
    creatorFormDialog.open();
  });

  button2.addEventListener("click", () => {
    creatorFormDialog.submissionPredicateFactory = (data) =>
      new Promise((resolve) => resolve(data));
    creatorFormDialog.open().then((data) => {
      let creator = insertCreatorInto({ name: data.creator }, dialogCreators);
      creator.children[0].addEventListener("click", () => {
        addDemonForm.creators.splice(
          addDemonForm.creators.indexOf(data.creator),
          1
        );
        dialogCreators.removeChild(creator);
      });

      addDemonForm.creators.push(data.creator);
    });
  });
}

// Lets list administrators change where the main list and the extended list end. The panel is only
// rendered for list administrators.
function setupListBracketsForm() {
  let formElement = document.getElementById("list-brackets-form");

  if (!formElement) return;

  let form = new Form(formElement);
  let listSize = formElement.querySelector("input[name=list_size]");
  let extendedListSize = formElement.querySelector(
    "input[name=extended_list_size]"
  );

  get("/api/v1/list_information/")
    .then((response) => {
      listSize.value = response.data.list_size;
      extendedListSize.value = response.data.extended_list_size;
    })
    .catch(displayError(form));

  form.onSubmit(() => {
    let data = {
      list_size: parseInt(listSize.value, 10),
      extended_list_size: parseInt(extendedListSize.value, 10),
    };

    put("/api/v1/list_information/", {}, data)
      .then(() => {
        form.setSuccess(tr("demonlist", "demon", "list-brackets-panel.success"));
        demonManager.refresh();
      })
      .catch(displayError(form));
  });

  return form;
}
