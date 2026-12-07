// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Andrea Lorenzani

package fixturekt

import com.fasterxml.jackson.annotation.JsonIgnore
import com.fasterxml.jackson.annotation.JsonProperty
import kotlinx.coroutines.flow.Flow
import name.andrealorenzani.contractbroker.ContractProvider
import org.springframework.http.ResponseEntity
import org.springframework.web.bind.annotation.GetMapping
import org.springframework.web.bind.annotation.PathVariable
import org.springframework.web.bind.annotation.PostMapping
import org.springframework.web.bind.annotation.RequestBody
import org.springframework.web.bind.annotation.RequestMapping
import org.springframework.web.bind.annotation.RequestParam
import org.springframework.web.bind.annotation.RestController
import org.springframework.web.client.RestClient

data class Book(
    val id: Long,
    val title: String,
    @JsonProperty("sub_title") val subtitle: String?,
    @JsonIgnore val secret: String = "",
    val tags: List<String> = emptyList(),
)

data class Stock(val count: Int)

@RestController
@RequestMapping(BookController.ROOT)
class BookController {
    @GetMapping("/{id}")
    suspend fun book(@PathVariable id: Long, @RequestParam lang: String?): Book = TODO()

    @GetMapping
    fun all(@RequestParam page: Int): Flow<Book> = TODO()

    @PostMapping
    suspend fun add(@RequestBody book: Book): ResponseEntity<Book> = TODO()

    @PostMapping("/touch")
    suspend fun touch() {}

    @GetMapping("/search")
    suspend fun search(query: String): List<Book> = TODO()

    companion object {
        const val ROOT = "/books"
    }
}

@ContractProvider("inventory")
class InventoryClient {
    private val client = RestClient.create("http://inventory")

    fun stock(id: Long): Stock? =
        client.get().uri("$PATH/{id}", id).retrieve().body(Stock::class.java)

    companion object {
        private const val PATH = "/stock"
    }
}
