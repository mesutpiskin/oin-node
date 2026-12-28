# Open Inference Network · Vision and purpose

## Vision

Make AI models accessible to more people by letting owners of personal computers and servers share computing capacity through an inference network.

## Purpose

Hardware owners should be able to choose and run models, control generation settings and grant other applications access. Researchers, academics and community projects with limited budgets or GPU capacity should be able to use those models. The long-term goal includes volunteer contributions and paid services.

This is also a learning project. The product owner will take part in technical decisions and experiments. Together we will examine how a model loads, how a prompt becomes a response and how settings affect speed, memory and output on real devices.

## First product · OIN Node

OIN Node is an installable inference application that runs independently of a central OIN service. The first target is Apple Silicon M-series Macs. LM Studio is a reference for local model management and usability. The owner approved the proposed OIN desktop layout, with navigation, a central work area and a settings panel. The application and repository use English.

The first MVP should let the user:

1. Load a compatible model obtained from Hugging Face, run it locally and observe Apple GPU usage.
2. Change model loading, context and generation settings in detail, then compare their effects in local chat.
3. Grant authorized applications access to the selected model over a standard HTTP API, then stop sharing it. The first API supports OpenAI-style model listing and text chat. Anthropic Messages is a later candidate.

**First success criterion.** A Mac mini at home runs the model and an ordinary web server on another device receives a real answer through the API. The consumer needs neither OIN nor model weights. Turning sharing off ends remote access and allows local use to continue.

## Later product · Open Inference Network

Different computers and servers could eventually join the network through OIN Node. A central reverse proxy and middleware operated by the project owner would route authorized requests to a suitable provider and model. This phase would address access policies, usage metering, billing and allocation of volunteer capacity.

For example, a Mac mini and a computer with an NVIDIA GPU could each serve a model. The pool would combine their available inference capacity. Initially each request would run on one device. Cross-device model partitioning, pooled memory and remote general-purpose code execution fall outside the first MVP.

## Decision boundaries

The first release focuses on the Mac client and direct API access on a private network. The owner approved two devices on one private network (D1), OpenAI-style listing and chat (D2), the core settings in PRD §5 (D3), and a pinned verified starter model plus compatible local GGUF import (D4). Broader infrastructure, payments, other operating systems and multi-device parallel computation belong to later phases. Technology choices and the release schedule are separate decisions. Present changes to the visual design for owner approval.
